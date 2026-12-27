# tfb-validation

Evaluate time-series forecasts, audit label overlap and reconstruct decision timing independently of a trading engine.

[crates.io](https://crates.io/crates/tfb-validation) · [API reference](https://docs.rs/tfb-validation/latest/tfb_validation/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-validation)

```sh
cargo add tfb-validation
```

Rust 1.85 or later. The algorithms use safe Rust and run locally.

## Check if an order could be submitted in time

```rust
use tfb_validation::{audit_look_ahead, LookAheadInput, Fact, Entry, Exit, Verdict};
let x = LookAheadInput {
    decision: 9, delay: 1,
    facts: vec![Fact { id: "report".into(), observed: 7, public_at: 8, received: Some(10) }],
    entries: vec![
        Entry { id: "first".into(), cutoff: 11, at: 12, price: 100 },
        Entry { id: "second".into(), cutoff: 14, at: 15, price: 110 },
    ],
    exit: Exit { at: 19, price: 121 },
};
let report = audit_look_ahead(&x)?;
assert_eq!(report.verdict, Verdict::LateInput);
assert_eq!(report.arrival, Some(11));
assert_eq!(report.replay_entry.as_deref(), Some("second"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Arrival exactly at the cutoff misses the opportunity. An unverified receipt prevents replay. A late input takes priority over an unverified one in the verdict. Gross returns use a common exit and are expressed in basis points.

## Purge labels that overlap the held-out interval

```rust
use tfb_validation::{Span, PurgeInput, purged_folds};
let events = vec![Span { start: 0, end: 3 }, Span { start: 1, end: 2 },
                  Span { start: 2, end: 4 }, Span { start: 3, end: 5 }];
let out = purged_folds(&PurgeInput { events, folds: 2 })?;
assert_eq!(out.folds[0].purged, [2]);
assert_eq!(out.folds[0].train, [3]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Indices start at zero. A label includes its start and excludes its end. Purged folds may still include later training observations. Use a forward evaluation when training must precede deployment. A nonempty training set alone does not rule out leakage.

## Compare forecasts before updating the window

```rust
use tfb_validation::{rolling_backtest, RollingInput};
let x = RollingInput { returns_bps: vec![-2, 4, -6, 8, 10], short: 2, long: 4 };
let out = rolling_backtest(&x)?;
assert_eq!(out.rows[0].short_variance, 50.0);
assert_eq!(out.rows[0].long_variance, 30.0);
assert_eq!(out.rows[0].proxy, 100.0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## What each evaluation measures

| Topic | Call | Convention |
|---|---|---|
| D40-F01-A01 | `expanding_backtest` | Use observations at release plus delay. The latest available event supplies the naive forecast. Missing targets are excluded from scores. |
| D40-F01-A02 | `rolling_backtest` | Predict squared basis-point returns with two trailing means of squares. A zero prediction makes the aggregate QLIKE difference undefined. |
| D40-F01-A03 | `walk_forward` | Score long or flat windows from cash. Compare exact rational growth factors using Rust big integers, then deploy the smallest tied winner. Carry positions across blocks and charge fees only on changes. |
| D40-F01-A04 | `purged_folds` | Balance contiguous test groups, then remove intersecting labels. |
| D40-F01-A06 | `audit_embargo` | Purge labels before checking lookbacks. Report prevented, missed and unnecessary exclusions. |
| D40-F02-A01 | `audit_look_ahead` | Check observation, publication, receipt, delay, cutoff and fill in one integer time unit. |

The input types use Serde with camelCase keys and closed schemas. Null is distinct from zero. Deserialization rejects invalid shapes and out-of-type numbers. Domain failures return a field, a short reason code and an optional zero-based index. The lesson limits are 50,000 observations for forecasts, 5,000 prices and 24 candidate windows for walk-forward, 2,000 labels for folds and embargoes and 4,096 facts or entries for timing audits.

[Reference scenarios and lessons](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md) · [Report an issue](https://github.com/IslamBaraka90/fintech-algorithms-rs/issues)
