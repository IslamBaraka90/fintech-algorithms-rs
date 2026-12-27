use crate::{Result, instant, require, text};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
/// Activity of one index snapshot or event version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    /// active.
    Active,
    /// cancelled.
    Cancelled,
}

/// Change to one index constituent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipAction {
    /// add.
    Add,
    /// delete.
    Delete,
}

/// One operation identified by security, independent of ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Membership operation.
    pub action: MembershipAction,
    /// Stable security ID.
    pub security_id: String,
}

/// A complete base membership at an immutable sequence and time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Base identity.
    pub snapshot_id: String,
    /// Contiguous version starting at one.
    pub revision: u64,
    /// Index identifier.
    pub index_id: String,
    /// UTC effective time.
    pub effective_at: String,
    /// UTC knowledge time.
    pub available_at: String,
    /// Last sequence incorporated.
    pub last_sequence: u64,
    /// Active or cancelled.
    pub status: RecordStatus,
    /// Unique constituents.
    pub security_ids: Vec<String>,
    /// Evidence source.
    pub source_id: String,
}

/// One revision of a sequenced index event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEvent {
    /// Stable event identifier.
    pub event_id: String,
    /// Contiguous version starting at one.
    pub revision: u64,
    /// Index identifier.
    pub index_id: String,
    /// Positive event sequence.
    pub sequence: u64,
    /// Add, delete, replace, rebalance, reconstitution or corporate_action in lowercase.
    pub event_type: String,
    /// Tie-breaker within an instant.
    pub effective_order: u64,
    /// UTC effective time.
    pub effective_at: String,
    /// UTC announcement time.
    pub announced_at: String,
    /// UTC knowledge time.
    pub available_at: String,
    /// Active or cancelled.
    pub status: RecordStatus,
    /// Changes with at most one operation per security.
    pub changes: Vec<Change>,
    /// Evidence source.
    pub source_id: String,
}

/// Index history with separate effective and knowledge cutoffs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MembershipInput {
    /// Index to reconstruct.
    pub index_id: String,
    /// Requested effective instant.
    pub effective_at: String,
    /// Information cutoff.
    pub known_at: String,
    /// Nonempty base history.
    pub snapshots: Vec<Snapshot>,
    /// Event revisions.
    pub events: Vec<IndexEvent>,
}

/// Half-open observed membership interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Interval {
    /// Security.
    pub security_id: String,
    /// Inclusive beginning or anchor time.
    pub valid_from: String,
    /// Exclusive end. None means open at the cutoff.
    pub valid_to: Option<String>,
}

/// Whether the history supports a unique answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipStatus {
    /// resolved.
    Resolved,
    /// incomplete.
    Incomplete,
    /// ambiguous.
    Ambiguous,
    /// unsupported.
    Unsupported,
}

/// Reconstructed constituents or an explicit reason for abstaining.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    /// Resolution outcome.
    pub status: MembershipStatus,
    /// Index identifier.
    pub index_id: String,
    /// Effective cutoff.
    pub effective_at: String,
    /// Knowledge cutoff.
    pub known_at: String,
    /// Selected anchor ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_snapshot_id: Option<String>,
    /// Selected anchor version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_revision: Option<u64>,
    /// Sorted members when resolved.
    pub security_ids: Vec<String>,
    /// Closed and open intervals.
    pub membership_intervals: Vec<Interval>,
    /// Applied IDs and revisions in order.
    pub applied_event_versions: Vec<String>,
    /// Visible cancellations.
    pub cancelled_event_ids: Vec<String>,
    /// Reasons for unresolved outcomes.
    pub diagnostics: Vec<String>,
    /// Unrecognized events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported_event_ids: Vec<String>,
}

impl Membership {
    fn stop(mut self, status: MembershipStatus, message: impl Into<String>) -> Self {
        self.status = status;
        self.diagnostics.push(message.into());
        self
    }
}
fn utc(value: &str) -> Result<i64> {
    let bytes = value.as_bytes();
    require(
        value.ends_with('Z')
            && bytes.get(10) == Some(&b'T')
            && (bytes.len() == 20
                || ((22..=27).contains(&bytes.len()) && bytes.get(19) == Some(&b'.'))),
        "timestamp",
        "expected UTC time through seconds or up to six fractional digits",
    )?;
    instant(value)
}
fn supported(name: &str) -> bool {
    matches!(
        name,
        "add" | "delete" | "replace" | "rebalance" | "reconstitution" | "corporate_action"
    )
}
const MAX: u64 = 9_007_199_254_740_991;
// Validate even future versions, then select the last visible revision of each identity.
trait Version {
    fn id(&self) -> &str;
    fn revision(&self) -> u64;
    fn available(&self) -> &str;
    fn effective(&self) -> &str;
    fn same_anchor(&self, other: &Self) -> bool;
    fn validate(&self, index: &str) -> Result<()>;
}
impl Version for Snapshot {
    fn id(&self) -> &str {
        &self.snapshot_id
    }
    fn revision(&self) -> u64 {
        self.revision
    }
    fn available(&self) -> &str {
        &self.available_at
    }
    fn effective(&self) -> &str {
        &self.effective_at
    }
    fn same_anchor(&self, o: &Self) -> bool {
        self.effective_at == o.effective_at && self.last_sequence == o.last_sequence
    }
    fn validate(&self, index: &str) -> Result<()> {
        text(&self.source_id)?;
        require(
            self.index_id == index && self.last_sequence <= MAX,
            "snapshot",
            "index or sequence invalid",
        )?;
        let mut seen = BTreeSet::new();
        for s in &self.security_ids {
            text(s)?;
            require(seen.insert(s), "security", "duplicate member")?
        }
        Ok(())
    }
}
impl Version for IndexEvent {
    fn id(&self) -> &str {
        &self.event_id
    }
    fn revision(&self) -> u64 {
        self.revision
    }
    fn available(&self) -> &str {
        &self.available_at
    }
    fn effective(&self) -> &str {
        &self.effective_at
    }
    fn same_anchor(&self, o: &Self) -> bool {
        self.effective_at == o.effective_at
            && self.sequence == o.sequence
            && self.event_type == o.event_type
            && self.effective_order == o.effective_order
    }
    fn validate(&self, index: &str) -> Result<()> {
        text(&self.source_id)?;
        text(&self.event_type)?;
        require(
            self.index_id == index
                && (1..=MAX).contains(&self.sequence)
                && self.effective_order <= MAX,
            "event",
            "index or sequence invalid",
        )?;
        require(
            utc(&self.available_at)? >= utc(&self.announced_at)?,
            "available_at",
            "preceded announcement",
        )?;
        let mut ids = BTreeSet::new();
        for c in &self.changes {
            text(&c.security_id)?;
            require(ids.insert(&c.security_id), "changes", "repeated security")?
        }
        let n = self.changes.len();
        let adds = self
            .changes
            .iter()
            .filter(|c| c.action == MembershipAction::Add)
            .count();
        let valid = if self.status == RecordStatus::Cancelled {
            n == 0
        } else {
            match self.event_type.as_str() {
                "add" => n == 1 && adds == 1,
                "delete" => n == 1 && adds == 0,
                "replace" => n == 2 && adds == 1,
                "rebalance" => n == 0,
                "reconstitution" | "corporate_action" => n > 0,
                _ => true,
            }
        };
        require(valid, "changes", "operations inconsistent with event")
    }
}
fn select<'a, T: Version>(
    rows: &'a [T],
    index: &str,
    effective: i64,
    known: i64,
) -> Result<Vec<(i64, &'a T)>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (i, v) in rows.iter().enumerate() {
        text(v.id())?;
        v.validate(index).map_err(|e| e.at(i))?;
        groups
            .entry(v.id())
            .or_default()
            .push((v, utc(v.available())?, utc(v.effective())?));
    }
    let mut out = vec![];
    for (_, mut revisions) in groups {
        revisions.sort_by_key(|v| v.0.revision());
        for (i, (v, t, _)) in revisions.iter().enumerate() {
            require(
                v.revision() == i as u64 + 1
                    && v.same_anchor(revisions[0].0)
                    && (i == 0 || *t > revisions[i - 1].1),
                "revision",
                "noncontiguous, changed identity or regressing time",
            )?;
        }
        if let Some(&(v, _, t)) = revisions
            .iter()
            .rev()
            .find(|r| r.1 <= known && r.2 <= effective)
        {
            out.push((t, v))
        }
    }
    Ok(out)
}
/// Reconstruct members from the newest eligible base and subsequent complete event sequence.
/// Missing evidence, overlapping identities and unsupported operations produce no partial set.
pub fn historical_constituents(x: &MembershipInput) -> Result<Membership> {
    use MembershipStatus::*;
    text(&x.index_id)?;
    require(!x.snapshots.is_empty(), "snapshots", "need a base history")?;
    let effective = utc(&x.effective_at)?;
    let known = utc(&x.known_at)?;
    let mut snapshots = select(&x.snapshots, &x.index_id, effective, known)?;
    let events = select(&x.events, &x.index_id, effective, known)?;
    snapshots.retain(|v| v.1.status == RecordStatus::Active);
    snapshots.sort_by_key(|v| (v.0, &v.1.snapshot_id));
    let mut out = Membership {
        status: Resolved,
        index_id: x.index_id.clone(),
        effective_at: x.effective_at.clone(),
        known_at: x.known_at.clone(),
        base_snapshot_id: None,
        base_revision: None,
        security_ids: vec![],
        membership_intervals: vec![],
        applied_event_versions: vec![],
        cancelled_event_ids: vec![],
        diagnostics: vec![],
        unsupported_event_ids: vec![],
    };
    let Some(&(start, base)) = snapshots.last() else {
        return Ok(out.stop(
            Incomplete,
            "no active base snapshot was available by knownAt and effective by effectiveAt",
        ));
    };
    for w in snapshots.windows(2) {
        if w[1].1.last_sequence < w[0].1.last_sequence {
            return Ok(out.stop(Ambiguous,format!("base snapshot {} regresses lastSequence relative to an earlier eligible snapshot",w[1].1.snapshot_id)));
        }
    }
    if snapshots.iter().filter(|v| v.0 == start).count() != 1 {
        return Ok(out.stop(
            Ambiguous,
            "multiple active base snapshots overlap at the latest effective instant",
        ));
    }
    out.base_snapshot_id = Some(base.snapshot_id.clone());
    out.base_revision = Some(base.revision);
    let mut active = vec![];
    let mut cancelled = vec![];
    let mut counts = BTreeMap::new();
    let mut unsupported = vec![];
    for (ts, e) in events {
        if e.sequence <= base.last_sequence {
            continue;
        }
        if ts <= start {
            return Ok(out.stop(Ambiguous,format!("event {} is effective at or before the base snapshot but claims a later sequence",e.event_id)));
        }
        *counts.entry(e.sequence).or_insert(0usize) += 1;
        if e.status == RecordStatus::Cancelled {
            cancelled.push(e.event_id.clone());
            continue;
        }
        if !supported(&e.event_type) {
            unsupported.push(e.event_id.clone());
        }
        active.push((ts, e));
    }
    if !unsupported.is_empty() {
        out.unsupported_event_ids = unsupported;
        return Ok(out.stop(Unsupported, "unsupported event types are present"));
    }
    if let Some((&n, _)) = counts.iter().find(|(_, ct)| **ct > 1) {
        return Ok(out.stop(
            Ambiguous,
            format!("multiple event identities claim sequence {n}"),
        ));
    }
    let mut missing = vec![];
    let mut next = base.last_sequence + 1;
    for &n in counts.keys() {
        if n - next > 10_000 || missing.len() as u64 + (n - next) > 10_000 {
            return Ok(out.stop(
                Incomplete,
                "event sequence gap exceeds 10000 entries; no gap was filled",
            ));
        }
        missing.extend((next..n).map(|x| x.to_string()));
        next = n + 1;
    }
    if !missing.is_empty() {
        return Ok(out.stop(
            Incomplete,
            format!(
                "event sequence gap at {}; no gap was filled",
                missing.join(", ")
            ),
        ));
    }
    let mut slots = BTreeMap::new();
    for (_, e) in &active {
        for c in &e.changes {
            let k = (
                &e.effective_at,
                e.effective_order.to_string(),
                &c.security_id,
            );
            *slots.entry(k).or_insert(0) += 1;
        }
    }
    if let Some(((t, o, id), _)) = slots.into_iter().find(|(_, ct)| *ct > 1) {
        return Ok(out.stop(
            Ambiguous,
            format!("conflicting same-instant evidence for {id} at {t}, order {o}"),
        ));
    }
    active.sort_by_key(|(t, e)| (*t, e.effective_order, e.sequence));
    let mut open: BTreeMap<_, _> = base
        .security_ids
        .iter()
        .map(|id| (id.clone(), base.effective_at.clone()))
        .collect();
    let mut intervals = vec![];
    let mut applied = vec![];
    for (_, e) in active {
        let mut changes: Vec<_> = e.changes.iter().collect();
        changes.sort_by_key(|c| (c.action == MembershipAction::Add, &c.security_id));
        for c in changes {
            let id = &c.security_id;
            if c.action == MembershipAction::Delete {
                let Some(from) = open.remove(id) else {
                    return Ok(out.stop(
                        Ambiguous,
                        format!("event {} deletes absent security {id}", e.event_id),
                    ));
                };
                intervals.push(Interval {
                    security_id: id.clone(),
                    valid_from: from,
                    valid_to: Some(e.effective_at.clone()),
                });
            } else if open.insert(id.clone(), e.effective_at.clone()).is_some() {
                return Ok(out.stop(
                    Ambiguous,
                    format!("event {} adds existing security {id}", e.event_id),
                ));
            }
        }
        applied.push(format!("{}@{}", e.event_id, e.revision));
    }
    out.security_ids = open.keys().cloned().collect();
    intervals.extend(open.into_iter().map(|(security_id, valid_from)| Interval {
        security_id,
        valid_from,
        valid_to: None,
    }));
    intervals.sort_by(|a, b| {
        (&a.security_id, &a.valid_from, &a.valid_to).cmp(&(
            &b.security_id,
            &b.valid_from,
            &b.valid_to,
        ))
    });
    out.membership_intervals = intervals;
    out.applied_event_versions = applied;
    out.cancelled_event_ids = cancelled;
    Ok(out)
}
