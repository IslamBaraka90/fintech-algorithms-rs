//! Independent execution examples, causality checks and accounting invariants.
use tfb_backtest::*;
fn bars(prices: &[(u64, u64)]) -> Vec<Bar> {
    prices
        .iter()
        .enumerate()
        .map(|(i, &(o, c))| Bar {
            open_at: i as u64 * 2,
            close_at: i as u64 * 2 + 1,
            open_cents: o,
            close_cents: c,
        })
        .collect()
}
#[test]
fn order_waits_for_next_open_and_last_is_unfilled() {
    let b = bars(&[(90, 100), (130, 140)]);
    let r = replay(Config::new(1000), &b, &[], |v| {
        Decision::Target(v.history.len() as u64)
    })
    .unwrap();
    assert!(r.records[0].execution.is_none());
    let trade = r.records[1].execution.as_ref().unwrap();
    assert_eq!(
        (trade.open_at, trade.price_cents, trade.requested),
        (2, Some(130), 1)
    );
    assert_eq!(r.equity_curve(), [1000, 1000, 1010]);
    assert_eq!(r.unfilled_target, Some(2));
    assert_eq!(r.records[1].account.shares, 1);
}
#[test]
fn both_sides_have_adverse_rounding() {
    let b = bars(&[(90, 99), (101, 103), (120, 110)]);
    let c = Config {
        initial_cash_cents: 1000,
        fee_bps: 10,
        slippage_bps: 5,
    };
    let r = replay(c, &b, &[], |v| {
        Decision::Target(if v.history.len() == 1 { 3 } else { 0 })
    })
    .unwrap();
    // Buy 3 at 102 + 1 commission. Sell at 119 less 1.
    assert_eq!(r.records[1].account.basis_cents, 307);
    assert_eq!((r.fees_cents, r.slippage_cents), (2, 6));
    assert_eq!(r.records[2].account.realized_pnl_cents, 49);
    assert_eq!(r.equity_curve(), [1000, 1000, 1002, 1049]);
    r.audit().unwrap();
}
#[test]
fn partial_sale_allocates_all_basis() {
    let mut c = Config::new(1000);
    c.fee_bps = 1;
    let b = bars(&[(100, 100); 4]);
    let r = replay(c, &b, &[], |v| {
        Decision::Target([3, 2, 0, 0][v.history.len() - 1])
    })
    .unwrap();
    assert_eq!(r.records[2].account.basis_cents, 201);
    assert_eq!(r.records[2].account.realized_pnl_cents, -1);
    assert_eq!(r.records[3].account.basis_cents, 0);
    assert_eq!(r.records[3].account.realized_pnl_cents, -3);
    assert_eq!(r.records[3].equity_cents, 997);
}
#[test]
fn rejection_is_atomic_and_does_not_retry() {
    let mut c = Config::new(100);
    c.fee_bps = 1;
    let r = replay(c, &bars(&[(10, 11), (100, 200), (1, 1)]), &[], |v| {
        if v.history.len() == 1 {
            Decision::Target(1)
        } else {
            Decision::Hold
        }
    })
    .unwrap();
    assert_eq!(
        r.records[1].execution.as_ref().unwrap().outcome,
        Outcome::InsufficientCash
    );
    assert_eq!(r.fees_cents, 0);
    assert!(r.records[2].execution.is_none());
    assert_eq!(r.records[2].account, Account::funded(100));
    let (cash, order) = execute(c, Account::funded(100), r.bars[1], u64::MAX).unwrap();
    assert_eq!(cash, Account::funded(100));
    assert_eq!(order.unwrap().outcome, Outcome::InsufficientCash);
}
#[test]
fn one_cent_sale_cannot_round_to_zero() {
    let c = Config {
        initial_cash_cents: 20,
        fee_bps: 0,
        slippage_bps: 1,
    };
    let r = replay(c, &bars(&[(1, 1); 3]), &[], |v| {
        Decision::Target(u64::from(v.history.len() == 1))
    })
    .unwrap();
    assert_eq!(
        r.records[2].execution.as_ref().unwrap().outcome,
        Outcome::ZeroPrice
    );
    assert_eq!(r.records[2].account.shares, 1);
}
#[test]
fn late_correction_keeps_the_original_trade_absent() {
    let b = bars(&[(100, 100), (105, 105), (101, 101), (102, 104), (105, 103)]);
    let c = Correction {
        close_at: 3,
        available_at: 9,
        close_cents: 96,
    };
    let rule = |v: &View<'_>| {
        if v.history.len() >= 3 && v.history[..3].iter().map(|b| b.close_cents).sum::<u64>() < 303 {
            Decision::Target(1)
        } else {
            Decision::Hold
        }
    };
    let a = replay(Config::new(500), &b, &[], rule).unwrap();
    let r = replay(Config::new(500), &b, &[c], rule).unwrap();
    assert_eq!(a.records[..4], r.records[..4]);
    assert!(r.records[3].execution.is_none());
    assert_eq!(r.unfilled_target, Some(1));
    assert_eq!(r.bars, b);
    let mut revised = b.clone();
    revised[1].close_cents = 96;
    let hindsight = replay(Config::new(500), &revised, &[], rule).unwrap();
    assert_eq!(
        hindsight.records[3].execution.as_ref().unwrap().price_cents,
        Some(102)
    );
}
#[test]
fn ties_and_later_revisions() {
    let b = bars(&[(10, 11); 5]);
    let a = Correction {
        close_at: 1,
        available_at: 5,
        close_cents: 14,
    };
    let second = Correction {
        close_at: 3,
        available_at: 5,
        close_cents: 12,
    };
    let third = Correction {
        close_at: 1,
        available_at: 6,
        close_cents: 16,
    };
    let r = replay(Config::new(500), &b, &[a, second, third], |v| {
        Decision::Target(v.history[0].close_cents)
    })
    .unwrap();
    assert_eq!(r.records[2].corrections_applied, 2);
    assert_eq!(r.records[2].decision, Decision::Target(14));
    assert_eq!(r.records[3].decision, Decision::Target(16));
    for tape in [
        vec![a, a],
        vec![second, a],
        vec![Correction {
            available_at: 1,
            ..a
        }],
        vec![Correction { close_at: 2, ..a }],
    ] {
        assert!(replay(Config::new(500), &b, &tape, |_| Decision::Hold).is_err());
    }
}
#[test]
fn invalid_clocks_costs_and_overflow() {
    let good = bars(&[(10, 10); 2]);
    let mut bad = good.clone();
    bad[1].open_at = 1;
    let mut zero = good.clone();
    zero[1].close_cents = 0;
    for b in [vec![], bad, zero] {
        assert!(replay(Config::new(10), &b, &[], |_| Decision::Hold).is_err());
    }
    let mut c = Config::new(0);
    assert!(c.validate().is_err());
    c.initial_cash_cents = 1;
    c.slippage_bps = 10000;
    assert!(c.validate().is_err());
    assert!(
        replay(
            Config::new(10),
            &bars(&[(1, 1), (1, u64::MAX)]),
            &[],
            |_| Decision::Target(2)
        )
        .is_err()
    );
}
#[test]
fn deterministic_serialized_log_detects_changes() {
    let rule = |v: &View<'_>| Decision::Target((v.history.len() % 4) as u64);
    let r = replay(
        Config::new(500),
        &bars(&[(10, 11), (11, 12), (12, 10), (10, 9)]),
        &[],
        rule,
    )
    .unwrap();
    let mut copy: Replay = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(r, copy);
    copy.audit().unwrap();
    copy.reproduce(rule).unwrap();
    assert!(copy.reproduce(|_| Decision::Hold).is_err());
    copy.records[1].equity_cents += 1;
    assert_eq!(copy.audit().unwrap_err().index, Some(1));
    copy = r.clone();
    copy.fees_cents += 1;
    assert!(copy.audit().is_err());
    copy.records.clear();
    assert!(copy.audit().is_err());
}
#[test]
fn prefix_equivalence_and_independent_cash_ledger() {
    let b = bars(
        &(0..160)
            .map(|i| (110 + i * 13 % 17, 100 + i * 7 % 23))
            .collect::<Vec<_>>(),
    );
    let mut c = Config::new(1_000_000);
    c.slippage_bps = 2;
    c.fee_bps = 1;
    let rule = |v: &View<'_>| Decision::Target(v.history.last().unwrap().close_cents % 11);
    let r = replay(c, &b, &[], rule).unwrap();
    let mut cash = 1_000_000i64;
    let mut shares = 0i64;
    for (i, record) in r.records.iter().enumerate() {
        let prefix = replay(c, &b[..=i], &[], rule).unwrap();
        assert_eq!(prefix.records, r.records[..=i]);
        if i > 0 {
            let target = (b[i - 1].close_cents % 11) as i64;
            let change = target - shares;
            if change != 0 {
                cash -= change * (b[i].open_cents as i64 + change.signum()) + 1;
            }
            shares = target;
        }
        assert_eq!(record.account.cash_cents as i64, cash);
        assert_eq!(
            record.equity_cents as i64,
            cash + shares * b[i].close_cents as i64
        );
    }
}
#[test]
fn losing_path_measures_drawdown_from_funding() {
    let r = replay(
        Config::new(100),
        &bars(&[(100, 100), (100, 75), (75, 50)]),
        &[],
        |_| Decision::Target(1),
    )
    .unwrap();
    assert_eq!((r.maximum_drawdown, r.cumulative_return), (-0.5, -0.5));
    assert_eq!(r.unfilled_target, None);
}
