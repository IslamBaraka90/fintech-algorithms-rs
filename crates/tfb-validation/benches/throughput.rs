//! Standalone CPU benchmark. Run with cargo bench --bench throughput.
use std::hint::black_box;
use std::time::Instant;
use tfb_validation::*;

fn measure<T>(name: &str, iterations: u32, mut run: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(run());
    }
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(run());
    }
    println!(
        "{name} ({iterations} calls): {:?} per call",
        start.elapsed() / iterations
    );
}
fn main() {
    let x = ExpandingInput {
        levels: (0..256).map(Some).collect(),
        releases: (0..256).map(Some).collect(),
        delay: 2,
        min_train: 4,
        horizon: 1,
    };
    let r = RollingInput {
        returns_bps: vec![10; 256],
        short: 5,
        long: 20,
    };
    let w = WalkInput {
        opens_cents: (100..356).collect(),
        windows: vec![5, 10],
        train: 12,
        block: 20,
        fee_bps: 2,
    };
    let p = PurgeInput {
        events: (0..256)
            .map(|i| Span {
                start: i,
                end: i + 3,
            })
            .collect(),
        folds: 5,
    };
    let e = EmbargoInput {
        events: (0..256)
            .map(|i| Event {
                start: i,
                end: i + 3,
                history: i.min(5),
            })
            .collect(),
        test: vec![22, 23, 24],
        duration: 2,
    };
    let a = LookAheadInput {
        decision: 10,
        delay: 1,
        facts: vec![Fact {
            id: "x".into(),
            observed: 5,
            public_at: 6,
            received: Some(7),
        }],
        entries: vec![Entry {
            id: "y".into(),
            cutoff: 12,
            at: 14,
            price: 111,
        }],
        exit: Exit { at: 20, price: 123 },
    };
    measure("expanding_backtest", 1000, || {
        expanding_backtest(black_box(&x)).unwrap()
    });
    measure("rolling_backtest", 1000, || {
        rolling_backtest(black_box(&r)).unwrap()
    });
    measure("walk_forward", 1000, || {
        walk_forward(black_box(&w)).unwrap()
    });
    measure("purged_folds", 1000, || {
        purged_folds(black_box(&p)).unwrap()
    });
    measure("audit_embargo", 1000, || {
        audit_embargo(black_box(&e)).unwrap()
    });
    measure("audit_look_ahead", 1000, || {
        audit_look_ahead(black_box(&a)).unwrap()
    });
}
