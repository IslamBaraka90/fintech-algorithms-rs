//! Independent checks of freshness, correction chains, gaps and both clocks.
use serde_json::{Value, from_value, json};
use tfb_market_data::*;

fn stamp(second: u32) -> String {
    format!("2026-06-01T09:00:{second:02}Z")
}
fn quote() -> DetectorEvent {
    from_value(
        json!({"kind":"quote","session_id":"S","session_state":"ACTIVE","activity_expected":true,
        "observed_ts":stamp(1),"source_event_ts":stamp(0),"clock_sync_ok":true,"bid":10,"ask":11}),
    )
    .unwrap()
}
#[test]
fn quote_timeouts_at_equality_and_session_reset() {
    let cfg = DetectorConfig {
        max_source_event_age_ms: 3000.,
        max_transport_age_ms: 1000.,
        unchanged_threshold_ms: 2000.,
        heartbeat_timeout_ms: 2000.,
    };
    let mut detector = StaleQuoteDetector::new(cfg).unwrap();
    let mut e = quote();
    assert!(detector.process(&e).unwrap().usable_for_active_market);
    e.kind = EventKind::Check;
    e.observed_ts = stamp(3);
    assert_eq!(
        detector.process(&e).unwrap().reasons,
        ["UNCHANGED_DURATION", "BUSINESS_STALE"]
    );
    e.observed_ts = stamp(4);
    let late = detector.process(&e).unwrap();
    assert_eq!(
        late.reasons,
        [
            "SOURCE_EVENT_AGE",
            "UNCHANGED_DURATION",
            "HEARTBEAT_TIMEOUT",
            "BUSINESS_STALE"
        ]
    );
    e.kind = EventKind::Heartbeat;
    assert!(!detector.process(&e).unwrap().heartbeat_lost);
    e.session_id = "other".into();
    e.session_state = SessionState::Halted;
    let status = detector.process(&e).unwrap();
    assert_eq!(status.reasons, ["NO_QUOTE", "SESSION_HALTED"]);
    assert_eq!(status.source_event_age_ms, None);
    assert!(detector.process(&quote()).is_err());
    detector.reset();
    assert!(detector.process(&quote()).unwrap().usable_for_active_market);
}
#[test]
fn bad_clocks_and_prices_leave_quote_state_intact() {
    let mut d = StaleQuoteDetector::default();
    d.process(&quote()).unwrap();
    for case in 0..5 {
        let mut q = quote();
        q.observed_ts = stamp(5);
        match case {
            0 => q.clock_sync_ok = Some(false),
            1 => q.source_event_ts = Some(stamp(6)),
            2 => q.source_event_ts = Some("2026-06-01T08:59:59Z".into()),
            3 => q.bid = None,
            _ => q.ask = Some(-1.),
        }
        assert!(d.process(&q).is_err());
    }
    let mut q = quote();
    q.observed_ts = stamp(2);
    q.kind = EventKind::Check;
    let result = d.process(&q).unwrap();
    assert_eq!(result.unchanged_duration_ms, Some(1000));
    assert_eq!(result.last_transport_age_ms, Some(1000));
    assert!(
        StaleQuoteDetector::new(DetectorConfig {
            max_transport_age_ms: -1.,
            ..Default::default()
        })
        .is_err()
    );
}
fn event(id: &str, n: u32, action: &str, reference: &str) -> Value {
    let mut row = json!({"event_id":id,"trade_id":"A","instrument_id":"X","source_id":"V","session_id":"D",
        "sequence":n,"action":action,"receive_ts":stamp(n)});
    if !reference.is_empty() {
        row["ref_event_id"] = json!(reference)
    }
    if action == "NEW" || action == "CORRECT" {
        row["price"] = json!(n + 1);
        row["size"] = json!(10)
    }
    row
}
fn resolve(rows: Vec<Value>) -> Resolution {
    resolve_trades(&from_value::<Vec<_>>(json!(rows)).unwrap())
}
#[test]
fn source_sequence_controls_corrections_and_terminal_history() {
    let new = event("A", 1, "NEW", "");
    let mut replay = new.clone();
    replay["action"] = json!("new");
    replay["_local"] = json!(123);
    let correction = event("B", 2, "CORRECT", "A");
    let stale = event("C", 3, "CANCEL", "A");
    let terminal = event("D", 4, "ERROR", "B");
    let after = event("E", 5, "CORRECT", "D");
    let pending = event("F", 6, "ERROR", "unknown");
    let r = resolve(vec![
        pending, correction, new, stale, replay, after, terminal,
    ]);
    assert_eq!(r.versions.len(), 6);
    assert_eq!(r.audit.len(), 7);
    assert_eq!(r.audit[0]["decision"], "PENDING_REFERENCE");
    assert_eq!(r.audit[3]["decision"], "REJECT_STALE_REFERENCE");
    assert_eq!(r.audit[4]["decision"], "DROP_REPLAY");
    assert_eq!(r.audit[5]["decision"], "REJECT_TERMINAL");
    assert!(r.active.is_empty());
    assert_eq!(r.tombstones[0].chain, ["A", "B", "D"]);
    assert_eq!(r.tombstones[0].price, 3.);
    assert_eq!(r.tombstones[0].status, TradeStatus::Errored);
}
#[test]
fn both_sides_of_identity_and_sequence_conflicts_are_quarantined() {
    let a = event("A", 1, "NEW", "");
    let mut b = a.clone();
    b["size"] = json!(7);
    let c = event("C", 2, "NEW", "");
    let d = event("D", 2, "NEW", "");
    let r = resolve(vec![a, b, c, d, json!({})]);
    assert_eq!(r.audit.len(), 5);
    for row in &r.audit[..2] {
        assert_eq!(row["decision"], "CONFLICT_EVENT_ID");
    }
    for row in &r.audit[2..4] {
        assert_eq!(row["decision"], "CONFLICT_SEQUENCE");
    }
    assert_eq!(r.audit[4]["decision"], "REJECT_INVALID");
    assert!(r.states.is_empty());
    assert!(r.versions.is_empty());
}
#[test]
fn evidence_precedence_and_independence() {
    let mut r = GapRow {
        bar_state: BarState::Absent,
        session_status: SessionStatus::Open,
        halt_status: HaltStatus::Inactive,
        heartbeat_status: HeartbeatStatus::Healthy,
        sequence_status: SequenceStatus::Continuous,
        activity_status: ActivityStatus::NoTrades,
        activity_independent: false,
        evidence_ids: vec!["audit".into()],
    };
    let g = diagnose_gap(&r).unwrap();
    assert_eq!(g.classification, GapClass::Unknown);
    assert_eq!(g.warnings.len(), 1);
    r.activity_independent = true;
    assert_eq!(classify_gap(&r).unwrap(), GapClass::Inactive);
    r.heartbeat_status = HeartbeatStatus::Lost;
    assert_eq!(classify_gap(&r).unwrap(), GapClass::FeedOutage);
    r.halt_status = HaltStatus::Active;
    assert_eq!(classify_gap(&r).unwrap(), GapClass::ExpectedHalt);
    r.session_status = SessionStatus::Closed;
    assert_eq!(classify_gap(&r).unwrap(), GapClass::ClosedSession);
    r.evidence_ids = vec![" ".into()];
    assert!(classify_gap(&r).is_err());
}
fn record(id: &str, obs: u32, available: u32, revision: u64) -> BitemporalRecord {
    BitemporalRecord {
        entity: "X".into(),
        feature: "close".into(),
        record_id: id.into(),
        revision,
        observation_time: stamp(obs),
        available_at: stamp(available),
        value: revision as f64,
        extra: Fields::new(),
    }
}
#[test]
fn point_in_time_ties_audit_and_full_input_validation() {
    let mut rows = vec![
        record("a", 0, 2, 5),
        record("b", 0, 3, 1),
        record("c", 0, 3, 2),
        record("d", 0, 3, 2),
        record("late", 0, 4, 9),
        record("next", 1, 2, 0),
    ];
    let knowledge = "2026-06-01T11:00:03+02:00";
    assert_eq!(
        as_of_snapshot(&rows, knowledge, None).unwrap()[0].record_id,
        "next"
    );
    assert_eq!(
        as_of_snapshot(&rows, knowledge, Some(&stamp(0))).unwrap()[0].record_id,
        "d"
    );
    assert_eq!(
        leakage_audit(&rows, knowledge, None).unwrap()[0]
            .record
            .record_id,
        "late"
    );
    rows.reverse();
    assert_eq!(
        as_of_snapshot(&rows, knowledge, Some(&stamp(0))).unwrap()[0].record_id,
        "d"
    );
    assert!(as_of_snapshot(&rows, "2026-06-01", None).is_err());
    rows.push(record("late", 30, 31, 2));
    assert!(as_of_snapshot(&rows, knowledge, None).is_err());
    assert!(leakage_audit(&rows, knowledge, None).is_err());
}
fn snapshots() -> AdjustmentDriftInput {
    let row = PriceRow {
        date: "2026-05-31".into(),
        raw_price: 100.,
        adjusted_price: 100.,
    };
    let action = AdjustmentAction {
        event_id: "split".into(),
        effective_date: "2026-06-01".into(),
        available_at: stamp(2),
        status: "confirmed".into(),
        adjustment_multiplier: 0.5,
    };
    AdjustmentDriftInput {
        context: DriftContext {
            provider: "demo".into(),
            instrument_id: "ABC".into(),
            dataset: "daily".into(),
            basis_id: "split".into(),
            price_field: "close".into(),
            tolerance_bps: 0.,
            baseline_observed_at: stamp(1),
            candidate_observed_at: stamp(2),
        },
        baseline_rows: vec![row.clone()],
        candidate_rows: vec![PriceRow {
            adjusted_price: 50.,
            ..row
        }],
        actions: vec![action],
    }
}
#[test]
fn drift_uses_only_newly_known_actions_before_effective_date() {
    let mut input = snapshots();
    let classify = |v: &AdjustmentDriftInput| detect_adjustment_basis_drift(v).unwrap().state;
    assert_eq!(classify(&input), DriftState::ExpectedRestatement);
    for t in [1, 3] {
        input.actions[0].available_at = stamp(t);
        assert_eq!(classify(&input), DriftState::BasisDrift);
    }
    input.actions[0].available_at = stamp(2);
    input.actions[0].effective_date = "2026-05-31".into();
    assert_eq!(classify(&input), DriftState::BasisDrift);
    input.candidate_rows[0].adjusted_price = 100.;
    assert_eq!(classify(&input), DriftState::Stable);
}
#[test]
fn reject_ambiguous_or_disjoint_snapshots() {
    for case in 0..6 {
        let mut input = snapshots();
        match case {
            0 => input.actions.push(input.actions[0].clone()),
            1 => input.candidate_rows[0].date = "2026-02-29".into(),
            2 => input.candidate_rows[0].date = "2026-05-30".into(),
            3 => input.baseline_rows.push(input.baseline_rows[0].clone()),
            4 => input.context.candidate_observed_at = stamp(1),
            _ => input.baseline_rows[0].raw_price = 0.,
        }
        assert!(detect_adjustment_basis_drift(&input).is_err());
    }
}
