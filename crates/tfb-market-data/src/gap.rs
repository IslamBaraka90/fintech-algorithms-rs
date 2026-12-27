use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// Whether a bar has materialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarState {
    /// present.
    Present,
    /// absent.
    Absent,
    /// unknown.
    Unknown,
}

/// Trading calendar evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// open.
    Open,
    /// closed.
    Closed,
    /// unknown.
    Unknown,
    /// conflicting.
    Conflicting,
}

/// Official halt evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HaltStatus {
    /// active.
    Active,
    /// inactive.
    Inactive,
    /// unknown.
    Unknown,
    /// conflicting.
    Conflicting,
}

/// Connection liveness evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeartbeatStatus {
    /// healthy.
    Healthy,
    /// lost.
    Lost,
    /// unknown.
    Unknown,
    /// conflicting.
    Conflicting,
}

/// Message sequence evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SequenceStatus {
    /// continuous.
    Continuous,
    /// gap.
    Gap,
    /// unknown.
    Unknown,
    /// conflicting.
    Conflicting,
}

/// Trades observed through another path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    /// trades.
    Trades,
    /// no trades.
    NoTrades,
    /// unknown.
    Unknown,
    /// conflicting.
    Conflicting,
}

/// Classification of a candidate gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapClass {
    /// present.
    Present,
    /// closed session.
    ClosedSession,
    /// expected halt.
    ExpectedHalt,
    /// feed outage.
    FeedOutage,
    /// inactive.
    Inactive,
    /// bar builder error.
    BarBuilderError,
    /// unknown.
    Unknown,
    /// conflicting evidence.
    ConflictingEvidence,
}

/// Evidence about one candidate slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapRow {
    /// Materialization.
    pub bar_state: BarState,
    /// Calendar.
    pub session_status: SessionStatus,
    /// Halt evidence.
    pub halt_status: HaltStatus,
    /// Feed liveness.
    pub heartbeat_status: HeartbeatStatus,
    /// Feed continuity.
    pub sequence_status: SequenceStatus,
    /// Trade activity.
    pub activity_status: ActivityStatus,
    /// Whether trade evidence is independent of the missing bar path.
    pub activity_independent: bool,
    /// Nonempty references for this diagnosis.
    pub evidence_ids: Vec<String>,
}

/// Auditable decision for a single slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapDiagnosis {
    /// Winning diagnosis.
    pub classification: GapClass,
    /// First layer with a decisive rule.
    pub decisive_layer: String,
    /// Explanation of the applied rule.
    pub reason: String,
    /// Input evidence references.
    pub evidence_ids: Vec<String>,
    /// Any limitations of the evidence.
    pub warnings: Vec<String>,
}

/// Apply bar, calendar, market state, transport and independent activity checks in order.
pub fn diagnose_gap(r: &GapRow) -> Result<GapDiagnosis> {
    use GapClass::*;
    if r.evidence_ids.is_empty() || r.evidence_ids.iter().any(|v| v.trim().is_empty()) {
        return Err(Error::new("evidence_ids", "requires nonempty identifiers"));
    }
    let mut warnings = Vec::new();
    let (classification, layer, reason) = match r {
        _ if r.bar_state == BarState::Present => {
            (Present, "bar", "A validated bar is materialized.")
        }
        _ if r.bar_state == BarState::Unknown => {
            (Unknown, "bar", "Bar presence has not been established.")
        }
        _ if r.session_status == SessionStatus::Conflicting => (
            ConflictingEvidence,
            "session",
            "Calendar sources disagree about whether the slot belongs to a session.",
        ),
        _ if r.session_status == SessionStatus::Unknown => {
            (Unknown, "session", "Session membership is unavailable.")
        }
        _ if r.session_status == SessionStatus::Closed => (
            ClosedSession,
            "session",
            "Authoritative session evidence excludes this slot.",
        ),
        _ if r.halt_status == HaltStatus::Conflicting => (
            ConflictingEvidence,
            "market_state",
            "Market-status sources disagree about an active halt.",
        ),
        _ if r.halt_status == HaltStatus::Unknown => {
            (Unknown, "market_state", "Halt state is not known.")
        }
        _ if r.halt_status == HaltStatus::Active => (
            ExpectedHalt,
            "market_state",
            "An authoritative halt interval covers the missing slot.",
        ),
        _ if r.heartbeat_status == HeartbeatStatus::Conflicting
            || r.sequence_status == SequenceStatus::Conflicting =>
        {
            (
                ConflictingEvidence,
                "transport",
                "Transport-health evidence conflicts.",
            )
        }
        _ if r.heartbeat_status == HeartbeatStatus::Lost
            || r.sequence_status == SequenceStatus::Gap =>
        {
            (
                FeedOutage,
                "transport",
                "A lost heartbeat or sequenced-message gap is positive feed-failure evidence.",
            )
        }
        _ if r.heartbeat_status == HeartbeatStatus::Unknown
            || r.sequence_status == SequenceStatus::Unknown =>
        {
            (
                Unknown,
                "transport",
                "Feed continuity is not fully observed.",
            )
        }
        _ if r.activity_status == ActivityStatus::Conflicting => (
            ConflictingEvidence,
            "activity",
            "Activity sources disagree about whether trades occurred.",
        ),
        _ if r.activity_status == ActivityStatus::Unknown => {
            (Unknown, "activity", "Trade activity is not known.")
        }
        _ if !r.activity_independent => {
            warnings.push("Do not use the failed path to prove that no trades occurred.".into());
            (
                Unknown,
                "activity",
                "Activity evidence is not independent of the missing bar path.",
            )
        }
        _ if r.activity_status == ActivityStatus::NoTrades => (
            Inactive,
            "activity",
            "Independent activity evidence reports no trades in a healthy, open interval.",
        ),
        _ => (
            BarBuilderError,
            "construction",
            "Independent trade evidence exists, but the expected bar is absent.",
        ),
    };
    Ok(GapDiagnosis {
        classification,
        decisive_layer: layer.into(),
        reason: reason.into(),
        evidence_ids: r.evidence_ids.clone(),
        warnings,
    })
}
/// Return only the winning classification.
pub fn classify_gap(row: &GapRow) -> Result<GapClass> {
    Ok(diagnose_gap(row)?.classification)
}
