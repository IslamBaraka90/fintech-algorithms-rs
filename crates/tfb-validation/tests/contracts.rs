//! Invariants and independent boundary checks for the six research audits.
use tfb_validation::*;
#[test]
fn late_old_release_does_not_replace_latest_event() {
    let mut x = ExpandingInput {
        levels: vec![Some(10), Some(20), Some(30), None, Some(50)],
        releases: vec![Some(2), Some(1), Some(2), None, Some(4)],
        min_train: 1,
        horizon: 1,
        delay: 0,
    };
    let y = expanding_backtest(&x).unwrap();
    assert_eq!(y.rows[2].arrivals, [0, 2]);
    assert_eq!(y.rows[2].naive, Some(30));
    assert_eq!((y.waiting, y.missing_targets, y.scored), (1, 1, 2));
    x.delay = 10;
    let z = expanding_backtest(&x).unwrap();
    assert!(z.mean.is_none());
    x.releases[4] = Some(2);
    let err = expanding_backtest(&x).unwrap_err();
    assert_eq!((err.message, err.index), ("RELEASE", Some(4)));
}
#[test]
fn trailing_forecast_excludes_target() {
    let mut x = RollingInput {
        returns_bps: vec![1, 2, 3, 4, 5],
        short: 1,
        long: 3,
    };
    let a = rolling_backtest(&x).unwrap();
    x.returns_bps[3] = 0;
    let b = rolling_backtest(&x).unwrap();
    assert_eq!(a.rows[0].long_variance, b.rows[0].long_variance);
    assert_eq!(b.rows[0].short_variance, 9.);
    assert_eq!(b.zero_pairs, 1);
    assert_eq!(b.qlike_delta, None);
}
#[test]
fn refitting_has_a_gap_and_stable_ties() {
    let mut x = WalkInput {
        opens_cents: vec![100; 16],
        windows: vec![4, 2, 3],
        train: 3,
        block: 2,
        fee_bps: 5,
    };
    let a = walk_forward(&x).unwrap();
    assert_eq!(a.fits[0].winners, [2, 3, 4]);
    assert_eq!(a.fits[0].window, 2);
    assert_eq!(a.turnover, 0);
    let start = a.first;
    x.opens_cents[start..].fill(230);
    let b = walk_forward(&x).unwrap();
    assert_eq!(a.fits[0], b.fits[0]);
    assert_eq!(a.steps[0].position, b.steps[0].position);
    assert!(b.fits.iter().all(|f| f.train_mark + 1 == f.start));
}
#[test]
fn carried_position_pays_one_fee() {
    let x = WalkInput {
        opens_cents: (100..120).collect(),
        windows: vec![2],
        train: 3,
        block: 2,
        fee_bps: 100,
    };
    let y = walk_forward(&x).unwrap();
    assert_eq!(y.turnover, 1);
    assert_eq!(y.steps[0].fee, 0.01);
    assert!(y.fits.iter().skip(1).all(|f| f.carried == 1));
    assert!((y.wealth - 0.99 * y.gross).abs() < 1e-12);
}
#[test]
fn purge_matches_direct_interval_intersections() {
    for n in 2..60 {
        let events = (0..n)
            .map(|i| Span {
                start: i,
                end: i + 1 + (i * 13) % 7,
            })
            .collect();
        let x = PurgeInput {
            events,
            folds: (n as usize).min(5),
        };
        for fold in purged_folds(&x).unwrap().folds {
            for (i, a) in x.events.iter().enumerate() {
                let overlap = fold.test.iter().any(|&j| {
                    let b = &x.events[j];
                    a.start < b.end && b.start < a.end
                });
                assert_eq!(fold.train.contains(&i), !overlap);
                assert_eq!(fold.purged.contains(&i), overlap && !fold.test.contains(&i));
            }
        }
    }
}
#[test]
fn embargo_crossing_and_touching() {
    let mut x = EmbargoInput {
        events: vec![
            Event {
                start: 2,
                end: 4,
                history: 0,
            },
            Event {
                start: 4,
                end: 5,
                history: 0,
            },
            Event {
                start: 6,
                end: 7,
                history: 3,
            },
            Event {
                start: 8,
                end: 9,
                history: 4,
            },
        ],
        test: vec![0],
        duration: 2,
    };
    let y = audit_embargo(&x).unwrap();
    assert_eq!(y.minimum_duration, 3);
    assert_eq!(y.extra, [1]);
    assert_eq!(y.missed, [2]);
    x.duration = y.minimum_duration;
    let z = audit_embargo(&x).unwrap();
    assert_eq!(z.prevented, [2]);
    assert_eq!(z.train, [3]);
    x.test = vec![1, 1];
    assert_eq!(audit_embargo(&x).unwrap_err().message, "TEST");
}
#[test]
fn exact_cutoff_and_unverified_data() {
    let mut x = LookAheadInput {
        decision: 10,
        delay: 1,
        facts: vec![Fact {
            id: "x".into(),
            observed: 5,
            public_at: 9,
            received: Some(10),
        }],
        entries: vec![Entry {
            id: "A".into(),
            cutoff: 11,
            at: 12,
            price: 100,
        }],
        exit: Exit { at: 18, price: 110 },
    };
    let y = audit_look_ahead(&x).unwrap();
    assert_eq!(y.verdict, Verdict::MissedCutoff);
    assert!(y.replay_entry.is_none());
    x.delay = 0;
    assert_eq!(audit_look_ahead(&x).unwrap().verdict, Verdict::Eligible);
    x.facts[0].received = None;
    assert_eq!(audit_look_ahead(&x).unwrap().verdict, Verdict::Unverified);
    x.facts[0].public_at = 11;
    let z = audit_look_ahead(&x).unwrap();
    assert_eq!(z.verdict, Verdict::LateInput);
    assert!(z.arrival.is_none());
    x.facts.push(x.facts[0].clone());
    assert_eq!(audit_look_ahead(&x).unwrap_err().message, "DUPLICATE_FACT");
}
#[test]
fn closed_schema_requires_explicit_unknown_receipt() {
    let mut f = serde_json::json!({"id":"a","observed":0,"publicAt":1});
    assert!(serde_json::from_value::<Fact>(f.clone()).is_err());
    f["received"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<Fact>(f.clone()).is_ok());
    f["extra"] = true.into();
    assert!(serde_json::from_value::<Fact>(f).is_err());
}
