use crate::{Result, date, instant, require, text};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Terms of one version of an event notice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionMessage {
    /// Unique notice ID.
    pub message_id: String,
    /// Provider or authority.
    pub source: String,
    /// Higher ranks are more authoritative.
    pub source_rank: u64,
    /// Provider version.
    pub version: u64,
    /// Time notice became available.
    pub available_at: String,
    /// Calendar date of announcement.
    pub announcement_date: Option<String>,
    /// Calendar date of activation.
    pub effective_date: Option<String>,
    /// Preliminary, confirmed, completed, cancelled, withdrawn or replaced in lowercase.
    pub status: String,
    /// New, replacement, cancellation or withdrawal in lowercase.
    pub function: String,
    /// Prior notice ID for a replacement.
    pub supersedes: Option<String>,
}

/// Stable identity shared across event messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionKey {
    /// Event identifier.
    pub event_reference: String,
    /// Stable security identifier.
    pub security_id: String,
    /// Kind of event.
    pub event_type: String,
}

/// One provider notice for an event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionRecord {
    /// Event identity.
    #[serde(flatten)]
    pub key: ActionKey,
    /// Provider-specific fields.
    #[serde(flatten)]
    pub message: ActionMessage,
}

/// Notices for one event and a point-in-time query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReconciliationInput {
    /// Requested event.
    #[serde(flatten)]
    pub key: ActionKey,
    /// Inclusive knowledge time.
    pub as_of: String,
    /// All candidate records, including future ones.
    pub records: Vec<ActionRecord>,
}

/// One disagreement or date issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    /// Machine-readable conflict code.
    #[serde(rename = "type")]
    pub kind: String,
    /// Chosen value.
    pub selected: Option<String>,
    /// Alternative value.
    pub other: Option<String>,
    /// Source identifying this conflict.
    pub other_source: String,
}

/// Winning evidence and its limitations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reconciliation {
    /// Event identity.
    #[serde(flatten)]
    pub key: ActionKey,
    /// Query time.
    pub as_of: String,
    /// Lifecycle status with conflicts or ambiguity indicated.
    pub state: String,
    /// Leading notice, including ties.
    pub selected: Option<ActionMessage>,
    /// Active, effective and free of unresolved authority ties.
    pub applicable: bool,
    /// Disagreements in rank order.
    pub conflicts: Vec<Conflict>,
    /// All visible notices.
    pub eligible_message_ids: Vec<String>,
    /// All excluded future notices.
    pub future_message_ids: Vec<String>,
}

impl ActionMessage {
    fn validate(&self) -> Result<i64> {
        for s in [&self.message_id, &self.source] {
            text(s)?
        }
        for day in [&self.announcement_date, &self.effective_date]
            .into_iter()
            .flatten()
        {
            date(day)?
        }
        if let Some(ref id) = self.supersedes {
            text(id)?
        }
        require(
            matches!(
                self.status.as_str(),
                "preliminary" | "confirmed" | "completed" | "cancelled" | "withdrawn" | "replaced"
            ),
            "status",
            "unsupported status",
        )?;
        require(
            match self.function.as_str() {
                "new" => true,
                "replacement" => self.supersedes.is_some(),
                "cancellation" => self.status == "cancelled",
                "withdrawal" => self.status == "withdrawn",
                _ => false,
            },
            "function",
            "unsupported or inconsistent message function",
        )?;
        instant(&self.available_at)
    }
}
/// Choose the latest visible notice per source, then rank by authority,
/// availability, version and source. Effective dates use the UTC query date.
pub fn reconcile_corporate_action(x: &ReconciliationInput) -> Result<Reconciliation> {
    for s in [
        &x.key.event_reference,
        &x.key.event_type,
        &x.key.security_id,
    ] {
        text(s)?
    }
    let cutoff = instant(&x.as_of)?;
    let day = chrono::DateTime::from_timestamp_millis(cutoff)
        .ok_or(crate::Error::new("as_of", "invalid date"))?
        .date_naive()
        .to_string();
    let mut ids = BTreeSet::new();
    let mut eligible = vec![];
    let mut future = vec![];
    let mut latest = BTreeMap::<&str, (i64, &ActionMessage)>::new();
    for (i, r) in x.records.iter().enumerate() {
        let m = &r.message;
        require(
            r.key == x.key && ids.insert(&m.message_id),
            "record",
            "wrong identity or duplicate message",
        )
        .map_err(|e| e.at(i))?;
        let t = m.validate().map_err(|e| e.at(i))?;
        if t > cutoff {
            future.push(m.message_id.clone());
            continue;
        }
        eligible.push(m.message_id.clone());
        let prev = latest.entry(&m.source).or_insert((t, m));
        if (t, m.version, &m.message_id) > (prev.0, prev.1.version, &prev.1.message_id) {
            *prev = (t, m)
        }
    }
    eligible.sort();
    future.sort();
    let mut result = Reconciliation {
        key: x.key.clone(),
        as_of: x.as_of.clone(),
        state: "not-yet-known".into(),
        selected: None,
        applicable: false,
        conflicts: vec![],
        eligible_message_ids: eligible,
        future_message_ids: future,
    };
    let mut ranked: Vec<_> = latest.into_values().collect();
    ranked.sort_by_key(|(t, m)| {
        (
            Reverse(m.source_rank),
            Reverse(*t),
            Reverse(m.version),
            m.source.as_str(),
        )
    });
    let Some(&(_, best)) = ranked.first() else {
        return Ok(result);
    };
    result.selected = Some(best.clone());
    let mut tie = false;
    let mut conflict =
        |code: &str, selected: Option<String>, other: Option<String>, m: &ActionMessage| {
            result.conflicts.push(Conflict {
                kind: code.into(),
                selected,
                other,
                other_source: m.source.clone(),
            });
        };
    for &(_, m) in ranked.iter().skip(1) {
        if m.status != best.status {
            tie |= m.source_rank == best.source_rank;
            conflict(
                "status-conflict",
                Some(best.status.clone()),
                Some(m.status.clone()),
                m,
            );
        }
        if m.effective_date != best.effective_date {
            tie |= m.source_rank == best.source_rank;
            conflict(
                "effective-date-conflict",
                best.effective_date.clone(),
                m.effective_date.clone(),
                m,
            );
        }
    }
    let active = matches!(best.status.as_str(), "confirmed" | "completed");
    if active && best.effective_date.is_none() {
        conflict("missing-effective-date", None, None, best)
    }
    if best.effective_date.is_some() && best.effective_date < best.announcement_date {
        conflict(
            "effective-before-announcement",
            best.effective_date.clone(),
            best.announcement_date.clone(),
            best,
        )
    }
    let any = !result.conflicts.is_empty();
    let effective = best.effective_date.as_ref().is_some_and(|d| d <= &day);
    result.applicable = active && effective && !tie;
    result.state = match best.status.as_str() {
        _ if tie => "unresolved-authority-tie",
        s @ ("cancelled" | "withdrawn" | "preliminary") => s,
        _ if best.effective_date.is_none() => "incomplete",
        "completed" if any => "completed-with-conflicts",
        "completed" => "completed",
        _ if effective && any => "effective-with-conflicts",
        _ if effective => "effective",
        _ if any => "reconciled-with-conflicts",
        _ => "scheduled",
    }
    .into();
    Ok(result)
}
