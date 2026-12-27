use crate::{Fields, time};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Version of the teaching policy for corrections, cancellations and errors.
pub const POLICY_VERSION: &str = "synthetic-lifecycle-v2";

/// Last applied state of a trade chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TradeStatus {
    /// active.
    Active,
    /// canceled.
    Canceled,
    /// errored.
    Errored,
}

/// Terminal cancellation or error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tombstone {
    /// CANCEL or ERROR.
    pub action: String,
    /// Terminal event.
    pub event_id: String,
    /// Prior active head.
    pub ref_event_id: String,
}

/// Last applied trade version with its complete chain of event IDs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TradeState {
    /// Source, session, instrument and trade.
    pub trade_key: String,
    /// Provider.
    pub source_id: String,
    /// Session.
    pub session_id: String,
    /// Instrument.
    pub instrument_id: String,
    /// Trade.
    pub trade_id: String,
    /// Current chain state.
    pub status: TradeStatus,
    /// ID of the most recent applied event.
    pub head_event_id: String,
    /// Scoped head event.
    pub head_event_key: String,
    /// Last accepted price.
    pub price: f64,
    /// Last accepted integral size.
    pub size: f64,
    /// Applied IDs in source order.
    pub chain: Vec<String>,
    /// Terminal marker when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tombstone: Option<Tombstone>,
}

/// A complete replay report. Arrival order is retained separately from source sequence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resolution {
    /// Reconciliation policy.
    pub policy_version: String,
    /// Active trades only.
    pub active: Vec<TradeState>,
    /// All chains by scoped trade key.
    pub states: BTreeMap<String, TradeState>,
    /// Terminal chains.
    pub tombstones: Vec<TradeState>,
    /// Unresolved references in processing order.
    pub pending: Vec<Value>,
    /// Each eligible event with the head before and after.
    pub versions: Vec<Value>,
    /// Original records and validation messages.
    pub raw_history: Vec<Value>,
    /// One outcome per input, in arrival order.
    pub audit: Vec<Value>,
}

fn field<'a>(event: &'a Fields, name: &str) -> &'a str {
    event.get(name).and_then(Value::as_str).unwrap_or_default()
}
fn number(event: &Fields, name: &str) -> f64 {
    event.get(name).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn truthy(x: &Value) -> bool {
    match x {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.),
        _ => true,
    }
}
fn normalize(raw: &Fields) -> (Fields, Vec<String>) {
    let mut event = raw.clone();
    event.retain(|key, _| !key.starts_with('_'));
    let action = match raw.get("action") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.to_uppercase(),
        Some(v) => v.to_string().to_uppercase(),
    };
    event.insert("action".into(), json!(action));
    let mut errors = Vec::new();
    for key in [
        "source_id",
        "session_id",
        "instrument_id",
        "event_id",
        "trade_id",
        "action",
        "receive_ts",
    ] {
        if field(&event, key).trim().is_empty() {
            errors.push(format!("{key} must be a non-empty string"))
        }
    }
    if !matches!(action.as_str(), "NEW" | "CORRECT" | "CANCEL" | "ERROR") {
        errors.push("action must be NEW, CORRECT, CANCEL, or ERROR".into())
    }
    let seq = number(raw, "sequence");
    if seq.fract() != 0. || seq < 0. {
        errors.push("sequence must be a non-negative integer".into())
    }
    if time(field(raw, "receive_ts"), "receive_ts").is_err() {
        errors.push("receive_ts must be a valid timezone-bearing ISO timestamp".into())
    }
    if action == "NEW" && raw.get("ref_event_id").is_some_and(truthy) {
        errors.push("NEW must not carry ref_event_id".into())
    }
    if matches!(action.as_str(), "CORRECT" | "CANCEL" | "ERROR")
        && field(raw, "ref_event_id").trim().is_empty()
    {
        errors.push(format!("{action} requires ref_event_id"))
    }
    if matches!(action.as_str(), "NEW" | "CORRECT") {
        let (price, size) = (number(raw, "price"), number(raw, "size"));
        if !price.is_finite() || price <= 0. || size.fract() != 0. || size <= 0. {
            errors.push(format!(
                "{action} requires finite positive price and integer size"
            ))
        }
    } else if raw.contains_key("price") || raw.contains_key("size") {
        errors.push(format!("{action} must not replace price or size"))
    }
    (event, errors)
}

fn copy_fields(from: &Fields, to: &mut Value, keys: &[&str]) {
    for &k in keys {
        if let Some(v) = from.get(k) {
            to[k] = v.clone();
        }
    }
}
fn audit(i: usize, event: &Fields, decision: &str, reason: &str) -> Value {
    let mut row = json!({"arrival_index":i,"decision":decision,"reason":reason});
    copy_fields(event, &mut row, &["event_id", "trade_id"]);
    row
}
// JSON numbers 1 and 1.0 describe the same event in the reference runtime.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(x), Value::Object(y)) => same_event(x, y),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| same(l, r))
        }
        _ => a == b,
    }
}
fn same_event(a: &Fields, b: &Fields) -> bool {
    a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| same(x, y)))
}

#[derive(Default)]
struct Ledger {
    applied: BTreeMap<String, TradeState>,
    seen: BTreeMap<String, String>,
    versions: Vec<Value>,
    pending: Vec<Value>,
}
impl Ledger {
    fn apply(&mut self, i: usize, e: &Fields) -> Value {
        let source = field(e, "source_id");
        let session = field(e, "session_id");
        let id = field(e, "event_id");
        let trade = field(e, "trade_id");
        let instrument = field(e, "instrument_id");
        let action = field(e, "action");
        let reference = field(e, "ref_event_id");
        let ek = format!("{source}|{session}|{id}");
        let tk = format!("{source}|{session}|{instrument}|{trade}");
        let rk = format!("{source}|{session}|{reference}");
        self.seen.insert(ek.clone(), tk.clone());
        let current = self.applied.get_mut(&tk);
        let before = current.as_ref().map(|s| s.head_event_id.clone());
        let (decision, reason) = if action == "NEW" {
            if current.is_some() {
                (
                    "DROP_DUPLICATE_KEY",
                    "trade key already has an active or terminal chain",
                )
            } else {
                self.applied.insert(
                    tk.clone(),
                    TradeState {
                        trade_key: tk.clone(),
                        source_id: source.into(),
                        session_id: session.into(),
                        instrument_id: instrument.into(),
                        trade_id: trade.into(),
                        status: TradeStatus::Active,
                        head_event_id: id.into(),
                        head_event_key: ek.clone(),
                        price: number(e, "price"),
                        size: number(e, "size"),
                        chain: vec![id.into()],
                        tombstone: None,
                    },
                );
                ("APPLY_NEW", "first valid NEW for this scoped trade key")
            }
        } else {
            match (self.seen.get(&rk), current) {
                (None, _) => (
                    "PENDING_REFERENCE",
                    "referenced event is missing, quarantined, or not yet valid in source sequence",
                ),
                (Some(key), _) if *key != tk => (
                    "REJECT_CROSS_KEY_REFERENCE",
                    "reference crosses instrument, trade, source, or session boundary",
                ),
                (_, None) => (
                    "PENDING_REFERENCE",
                    "referenced event did not produce an effective trade",
                ),
                (_, Some(s)) if s.status != TradeStatus::Active => (
                    "REJECT_TERMINAL",
                    "package policy does not reinstate canceled or erroneous trades",
                ),
                (_, Some(s)) if s.head_event_key != rk => (
                    "REJECT_STALE_REFERENCE",
                    "reference is not the current applied version",
                ),
                (_, Some(s)) => {
                    s.head_event_id = id.into();
                    s.head_event_key = ek.clone();
                    s.chain.push(id.into());
                    if action == "CORRECT" {
                        s.price = number(e, "price");
                        s.size = number(e, "size");
                        (
                            "APPLY_CORRECTION",
                            "correction references the current active version",
                        )
                    } else {
                        s.tombstone = Some(Tombstone {
                            action: action.into(),
                            event_id: id.into(),
                            ref_event_id: reference.into(),
                        });
                        if action == "CANCEL" {
                            s.status = TradeStatus::Canceled;
                            (
                                "APPLY_CANCEL",
                                "CANCEL creates a terminal tombstone under package policy",
                            )
                        } else {
                            s.status = TradeStatus::Errored;
                            (
                                "APPLY_ERROR",
                                "ERROR creates a terminal tombstone under package policy",
                            )
                        }
                    }
                }
            }
        };
        if decision == "PENDING_REFERENCE" {
            self.pending.push(
                json!({"event_key":ek,"trade_key":tk,"ref_event_id":reference,"action":action}),
            );
        }
        let after = self.applied.get(&tk).map(|s| &s.head_event_id);
        let mut version = json!({"event_key":ek,"trade_key":tk,"decision":decision,"head_before":before,"head_after":after});
        copy_fields(
            e,
            &mut version,
            &[
                "event_id",
                "action",
                "ref_event_id",
                "sequence",
                "price",
                "size",
            ],
        );
        self.versions.push(version);
        audit(i, e, decision, reason)
    }
}

/// Resolve a raw event tape under the synthetic lifecycle policy. Invalid inputs,
/// replays and ambiguous identities remain visible in the returned audit.
/// Identifiers should exclude the scoped key separator `|`.
pub fn resolve_trades(input: &[Fields]) -> Resolution {
    let mut outcomes = vec![Value::Null; input.len()];
    let mut raw_history = Vec::with_capacity(input.len());
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (i, raw) in input.iter().enumerate() {
        let (event, errors) = normalize(raw);
        raw_history.push(json!({"arrival_index":i,"event":raw,"validation_errors":errors}));
        if !errors.is_empty() {
            outcomes[i] = audit(i, raw, "REJECT_INVALID", &errors.join("; "));
        } else {
            groups
                .entry((
                    field(raw, "source_id"),
                    field(raw, "session_id"),
                    field(raw, "event_id"),
                ))
                .or_default()
                .push((i, event));
        }
    }
    let mut ordered = BTreeMap::<_, Vec<_>>::new();
    for ((source, session, _), group) in groups {
        let conflict = group
            .iter()
            .skip(1)
            .any(|(_, e)| !same_event(&group[0].1, e));
        for (j, (i, e)) in group.into_iter().enumerate() {
            if conflict {
                outcomes[i] = audit(
                    i,
                    &e,
                    "CONFLICT_EVENT_ID",
                    "same scoped event_id arrived with different payloads; all variants quarantined",
                );
            } else if j != 0 {
                outcomes[i] = audit(
                    i,
                    &e,
                    "DROP_REPLAY",
                    "byte-equivalent normalized event_id already retained",
                );
            } else {
                // Nonnegative finite integers have the same ordering as their IEEE bits.
                let sequence = number(&e, "sequence").abs().to_bits();
                ordered
                    .entry((source, session, sequence))
                    .or_default()
                    .push((i, e));
            }
        }
    }
    let mut ledger = Ledger::default();
    for group in ordered.into_values() {
        let conflict = group.len() > 1;
        for (i, e) in group {
            outcomes[i] = if conflict {
                audit(
                    i,
                    &e,
                    "CONFLICT_SEQUENCE",
                    "two event IDs share one source/session sequence; ordering is ambiguous",
                )
            } else {
                ledger.apply(i, &e)
            };
        }
    }
    let (active, tombstones) = ledger
        .applied
        .values()
        .cloned()
        .partition(|s| s.status == TradeStatus::Active);
    Resolution {
        policy_version: POLICY_VERSION.into(),
        active,
        states: ledger.applied,
        tombstones,
        pending: ledger.pending,
        versions: ledger.versions,
        raw_history,
        audit: outcomes,
    }
}
