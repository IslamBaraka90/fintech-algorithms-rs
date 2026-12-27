use crate::{Error, Fields, Result, time};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use tfb_types::finite;

/// An observation with a separate clock for when it became known.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BitemporalRecord {
    /// Entity or instrument.
    pub entity: String,
    /// Measured property.
    pub feature: String,
    /// Instant represented by this value.
    pub observation_time: String,
    /// Instant this revision was available to the consumer.
    pub available_at: String,
    /// Nonnegative version.
    pub revision: u64,
    /// Finite observation.
    pub value: f64,
    /// Globally unique record identifier.
    pub record_id: String,
    /// Supplementary provider fields.
    #[serde(flatten)]
    pub extra: Fields,
}

/// Observation blocked by the knowledge cutoff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Leakage {
    /// Rejected revision.
    #[serde(flatten)]
    pub record: BitemporalRecord,
    /// Machine-readable explanation.
    pub reason: String,
}

fn visit(
    records: &[BitemporalRecord],
    knowledge: &str,
    valid: Option<&str>,
    mut consume: impl FnMut(usize, i64, i64, bool),
) -> Result<()> {
    let cutoff = time(knowledge, "knowledge_time")?;
    let horizon = time(valid.unwrap_or(knowledge), "valid_time")?;
    let mut seen = HashSet::new();
    for (i, r) in records.iter().enumerate() {
        for (name, v) in [
            ("entity", &r.entity),
            ("feature", &r.feature),
            ("record_id", &r.record_id),
        ] {
            if v.is_empty() {
                return Err(Error::new(name, "empty identifier").at(i));
            }
        }
        if !seen.insert(&r.record_id) {
            return Err(Error::new("record_id", "duplicate").at(i));
        }
        finite("value", r.value).map_err(|e| e.at(i))?;
        let observation = time(&r.observation_time, "observation_time").map_err(|e| e.at(i))?;
        let available = time(&r.available_at, "available_at").map_err(|e| e.at(i))?;
        if observation <= horizon {
            let times = tfb_types::ObservationTimes {
                observation_ms: observation,
                available_ms: available,
            };
            consume(i, observation, available, times.visible_at(cutoff, horizon))
        }
    }
    Ok(())
}
/// Take the latest known observation per entity and feature, sorted by key.
/// Both cutoffs are inclusive. Valid time defaults to knowledge time.
/// Ties use availability, then revision, then greatest record ID in Rust string order.
pub fn as_of_snapshot(
    records: &[BitemporalRecord],
    knowledge_time: &str,
    valid_time: Option<&str>,
) -> Result<Vec<BitemporalRecord>> {
    let mut best = BTreeMap::new();
    visit(
        records,
        knowledge_time,
        valid_time,
        |i, obs, avail, known| {
            if !known {
                return;
            }
            let r = &records[i];
            let candidate = (obs, avail, r.revision, &r.record_id, i);
            let winner = best.entry((&r.entity, &r.feature)).or_insert(candidate);
            if candidate > *winner {
                *winner = candidate;
            }
        },
    )?;
    Ok(best
        .into_values()
        .map(|(_, _, _, _, i)| records[i].clone())
        .collect())
}
/// Return revisions inside valid time that had not arrived by knowledge time, in input order.
pub fn leakage_audit(
    records: &[BitemporalRecord],
    knowledge_time: &str,
    valid_time: Option<&str>,
) -> Result<Vec<Leakage>> {
    let mut out = Vec::new();
    visit(records, knowledge_time, valid_time, |i, _, _, known| {
        if !known {
            let mut record = records[i].clone();
            record.extra.remove("reason");
            out.push(Leakage {
                record,
                reason: "available_after_query_time".into(),
            })
        }
    })?;
    Ok(out)
}
