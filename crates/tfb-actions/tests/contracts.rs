//! Cash, revision, event ordering and abstention boundaries.
use serde::de::DeserializeOwned;
use tfb_actions::*;
fn example<T: DeserializeOwned>(name: &str) -> T {
    let v: serde_json::Value = serde_json::from_str(include_str!("sample.json")).unwrap();
    serde_json::from_value(v[name].clone()).unwrap()
}
#[test]
fn reverse_split_preserves_pre_event_value() {
    let mut x = SplitInput {
        prices: vec![10., 40.],
        volumes: vec![100., 25.],
        event_index: 1,
        post_split_shares_per_pre_split_share: 0.25,
    };
    let out = backward_split_adjustment(&x).unwrap();
    assert_eq!(out.adjusted_prices, [40., 40.]);
    assert_eq!(out.adjusted_volumes, [25., 25.]);
    assert_eq!(
        out.adjusted_prices[0] * out.adjusted_volumes[0],
        x.prices[0] * x.volumes[0]
    );
    for v in [1., 0., -1., f64::NAN, f64::INFINITY] {
        x.post_split_shares_per_pre_split_share = v;
        assert!(backward_split_adjustment(&x).is_err());
    }
    x.post_split_shares_per_pre_split_share = 2.;
    x.volumes.pop();
    assert!(backward_split_adjustment(&x).is_err());
}
#[test]
fn same_day_dividends_and_net_basis() {
    let mut d: DividendInput = example("dividend");
    d.event_revisions.truncate(1);
    d.observations.truncate(3);
    let mut second = d.event_revisions[0].clone();
    second.event_id = "SYNTH-B".into();
    second.gross_dividend = 0.5;
    d.event_revisions.push(second);
    let out = cash_dividend_adjustment(&d).unwrap();
    assert_eq!(out.event_adjustments.len(), 1);
    assert_eq!(out.return_links[1].total_return, 0.);
    assert!(out.return_links[1].price_return < 0.);
    assert_eq!(out.adjusted_prices[1], 99.);
    assert_eq!(out.adjusted_prices[2], 99.);
    d.return_variant = ReturnVariant::Net;
    assert_eq!(
        cash_dividend_adjustment(&d).unwrap().return_links[1].effective_dividend,
        2.55
    );
    d.event_revisions.push(d.event_revisions[0].clone());
    assert!(cash_dividend_adjustment(&d).is_err());
}
#[test]
fn future_revisions_and_fx_are_never_silently_used() {
    let mut d: DividendInput = example("dividend");
    d.event_revisions.truncate(1);
    let prior = cash_dividend_adjustment(&d).unwrap();
    let mut cancel = d.event_revisions[0].clone();
    cancel.revision = 2;
    cancel.status = DividendStatus::Cancelled;
    cancel.available_at = "2026-01-10T00:00:00Z".into();
    d.event_revisions.push(cancel);
    assert_eq!(cash_dividend_adjustment(&d).unwrap(), prior);
    d.as_of = d.event_revisions[1].available_at.clone();
    assert!(
        cash_dividend_adjustment(&d)
            .unwrap()
            .event_adjustments
            .is_empty()
    );
    d.event_revisions.pop();
    let r = &mut d.event_revisions[0];
    r.dividend_currency = "CAD".into();
    r.fx_observed_at = Some("2026-01-11T00:00:00Z".into());
    assert!(cash_dividend_adjustment(&d).is_err());
    d.event_revisions[0].fx_observed_at = Some(d.as_of.clone());
    assert!(cash_dividend_adjustment(&d).is_ok());
    d.event_revisions[0].gross_dividend = 102.;
    assert!(cash_dividend_adjustment(&d).is_err());
}
#[test]
fn membership_is_order_independent_and_abstains_on_gaps() {
    let mut x: MembershipInput = example("membership");
    let baseline = historical_constituents(&x).unwrap();
    assert_eq!(baseline.status, MembershipStatus::Resolved);
    x.events.reverse();
    assert_eq!(historical_constituents(&x).unwrap(), baseline);
    x.events.retain(|r| r.sequence != 1);
    let gap = historical_constituents(&x).unwrap();
    assert_eq!(gap.status, MembershipStatus::Incomplete);
    assert!(gap.security_ids.is_empty());
    x.known_at = "2024-01-01T00:00:00Z".into();
    assert_eq!(historical_constituents(&x).unwrap().base_snapshot_id, None);
}
#[test]
fn event_conflicts_versions_and_cancellations() {
    let mut x: MembershipInput = example("membership");
    x.events.truncate(1);
    let mut event = x.events[0].clone();
    event.event_id = "OTHER".into();
    x.events.push(event);
    assert_eq!(
        historical_constituents(&x).unwrap().status,
        MembershipStatus::Ambiguous
    );
    x.events[1].sequence = 2;
    assert!(historical_constituents(&x).unwrap().diagnostics[0].contains("conflicting"));
    x.events.pop();
    x.events[0].event_type = "unknown".into();
    assert_eq!(
        historical_constituents(&x).unwrap().status,
        MembershipStatus::Unsupported
    );
    x.events[0].status = RecordStatus::Cancelled;
    x.events[0].changes.clear();
    let r = historical_constituents(&x).unwrap();
    assert_eq!(r.cancelled_event_ids, ["EV-001"]);
    assert!(!r.security_ids.contains(&"SEC:E".into()));
    x.events[0].revision = 2;
    assert!(historical_constituents(&x).is_err());
}
#[test]
fn authoritative_ties_and_visible_cutoff() {
    let mut x: ReconciliationInput = example("notices");
    x.records.truncate(2);
    x.records[0].message.source_rank = 2;
    x.as_of = "2026-07-20T10:00:00Z".into();
    let tie = reconcile_corporate_action(&x).unwrap();
    assert_eq!(tie.state, "unresolved-authority-tie");
    assert!(!tie.applicable);
    x.records[1].message.source_rank = 3;
    assert!(reconcile_corporate_action(&x).unwrap().applicable);
    x.as_of = "2026-07-16T00:00:00+01:00".into();
    assert!(!reconcile_corporate_action(&x).unwrap().applicable);
    x.as_of = "2026-07-16T00:00:00Z".into();
    assert!(reconcile_corporate_action(&x).unwrap().applicable);
    x.records[0].message.function = "replacement".into();
    assert!(reconcile_corporate_action(&x).is_err());
}
