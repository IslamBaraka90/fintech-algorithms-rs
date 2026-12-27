# tfb-backtest

A deterministic, single-instrument simulator for a fully funded long-only account. Your Rust function makes a decision at each close. The next listed open is the earliest execution opportunity.

[crates.io](https://crates.io/crates/tfb-backtest) · [API reference](https://docs.rs/tfb-backtest/latest/tfb_backtest/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-backtest)

```sh
cargo add tfb-backtest
```

Rust 1.85 or later. The algorithms use safe Rust and run locally.

## Run a round trip

```rust
use tfb_backtest::{Bar, Config, Decision, View, replay};

let bars = [
    Bar { open_at: 1, close_at: 2, open_cents: 98, close_cents: 100 },
    Bar { open_at: 3, close_at: 4, open_cents: 105, close_cents: 110 },
    Bar { open_at: 5, close_at: 6, open_cents: 112, close_cents: 111 },
];
let rule = |view: &View<'_>| match view.history.len() {
    1 => Decision::Target(2),
    2 => Decision::Target(0),
    _ => Decision::Hold,
};
let run = replay(Config::new(1_000), &bars, &[], rule)?;
assert_eq!(run.equity_curve(), [1_000, 1_000, 1_010, 1_014]);
assert_eq!(run.records[2].account.realized_pnl_cents, 14);
run.audit()?;
run.reproduce(rule)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The first decision buys two shares at 105 cents on the second open. The next decision sells both at 112 cents on the third open. Set `fee_bps` and `slippage_bps` in `Config` to model costs. One basis point is 0.01%.

## Replay a late correction

```rust
use tfb_backtest::{Bar, Config, Correction, Decision, replay};
let bars = [
    Bar { open_at: 1, close_at: 2, open_cents: 99, close_cents: 105 },
    Bar { open_at: 3, close_at: 4, open_cents: 101, close_cents: 100 },
];
let correction = Correction { close_at: 2, available_at: 4, close_cents: 96 };
let run = replay(Config::new(500), &bars, &[correction], |view| {
    if view.history[0].close_cents < 100 { Decision::Target(1) }
    else { Decision::Hold }
})?;
assert_eq!(run.records[0].decision, Decision::Hold);
assert_eq!(run.unfilled_target, Some(1));
assert_eq!(run.records[1].account.shares, 0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Execution contract

1. Supply strictly ordered nonoverlapping bars with positive integer prices in cents. Use one clock for opens, closes and revision availability. Original closes are visible at their close. Sort corrections uniquely by availability, then original close. A revision must arrive after the close it replaces.
2. At the next listed open, attempt the previous target once. Trade only the change in whole shares. A repeated target does nothing. Insufficient cash or a sale price rounded to zero leaves the account unchanged. The log records the rejection. There are no retries.
3. Round adverse slippage up to a whole cent per share. Add it to purchases or subtract it from sales. Round commission up to a cent on the resulting total order value. Rejections incur no costs. Overflow returns an error.
4. Mark the position at the current close. Purchase fees enter the cost basis. Partial sales release the proportional basis rounded down, leaving any remainder with the position. Each row verifies that initial cash plus realized and unrealized profit equals equity.
5. Apply visible corrections to the strategy's historical view. They never reprice earlier executions or rewrite past marks. Supply a deterministic strategy using only that view. The callback can still capture external data, so callers must avoid reading the future.
6. A final pending target is reported without a fill. Open positions remain marked to market. The equity path includes initial funding. [tfb-performance](https://docs.rs/tfb-performance/) computes decimal return and signed drawdown in `f64`. Integer balances retain exact cents even above the range where floating-point statistics can distinguish every cent.

## Reproducibility and scope

Save `Replay` using Serde. For JSON use `serde_json` with `float_roundtrip` to preserve the floating-point summary exactly. `audit` recalculates the ledger from the recorded decisions. `reproduce` also reruns your strategy. Retain the source version, strategy parameters and input provenance alongside the report. These checks cannot authenticate a modified input tape.

This small research model assumes sufficient liquidity and consistent share units. It has no broker connection, margin, short sales, partial fills, automatic corporate actions or external cash flows. Model splits before replay on a consistent basis. No trading recommendations are made.

[Eight-crate example](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/verification/examples/research.rs) · [Research validation](https://docs.rs/tfb-validation/) · [Report an issue](https://github.com/IslamBaraka90/fintech-algorithms-rs/issues)
