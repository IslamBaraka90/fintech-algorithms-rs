# tfb-performance

Measure returns, risk and underwater periods for a portfolio or a simulator. Inputs are ordered, equally spaced observations in one currency. Returns are decimals.

[crates.io](https://crates.io/crates/tfb-performance) · [API reference](https://docs.rs/tfb-performance/latest/tfb_performance/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-performance)

```sh
cargo add tfb-performance
```

Rust 1.85 or later. The algorithms use safe Rust and run locally.

## Measure an external equity curve

Include the starting balance. Later balances must be finite and nonnegative. There are no deposits or withdrawals. A single starting value has zero change and drawdown.

```rust
use tfb_performance::{cumulative_return, maximum_drawdown, worst_decline};
let equity = [10_000., 11_000., 9_500., 12_000.];
assert!((cumulative_return(&equity)? - 0.20).abs() < 1e-12);
assert!((maximum_drawdown(&equity)? + 1_500. / 11_000.).abs() < 1e-12);
let loss = worst_decline(&equity)?;
assert_eq!((loss.peak, loss.trough, loss.recovery), (1, 2, Some(3)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Compare endpoints and compound changes

```rust
use tfb_performance::{ReturnInput, simple_return, holding_period_return};
let change = simple_return(&ReturnInput::new(100., 125.))?;
assert_eq!(change.percentage_return, 25.);
let path = ReturnInput::holding(100., vec![0.25, -0.20]);
assert_eq!(holding_period_return(&path)?.ending_value, 100.);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Estimate volatility and track declines as returns arrive

```rust
use tfb_performance::{DrawdownStream, drawdown_path, sample_volatility};
let r = [-0.25, 0.0, 0.25];
let v = sample_volatility(&r, 12.)?;
assert_eq!(v.periodic_volatility, 0.25);
let mut live = DrawdownStream::default();
for &x in &r { live.update(x)?; }
assert_eq!(live.maximum_drawdown(), drawdown_path(&r)?.maximum_drawdown);
assert_eq!(live.maximum_drawdown(), -0.25);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Conventions

| Lesson | Function | Rule |
|---|---|---|
| D00-F02-A06 | `simple_return` | Two positive endpoints. Also returns percentage points. |
| D00-F02-A08 | `holding_period_return` | Multiply growth factors in order. Each return must exceed −100%. |
| D00-F11-A01 | `volatility` | Sample standard deviation with divisor n − 1. Multiply by √frequency to annualize. |
| D00-F11-A03 | `drawdown` | Wealth starts at one. Declines are signed and include the first period. |

The lesson inputs preserve camelCase JSON fields through Serde. Both risk lessons check two or more aligned observations and a positive frequency. The benchmark is only checked for alignment and finite values. Use `sample_volatility` and `drawdown_path` directly for unpaired data. The drawdown lesson allows any finite return, including a wipeout or losses beyond initial wealth. A negative wealth value can produce a drawdown below −100%. The equity helpers use nonnegative observations.

Errors report a field and, where applicable, a zero-based row. Nonfinite results and unrepresentable positive compound values return an error. Statistics use `f64`. Square-root annualization assumes comparable uncorrelated periods. Cash flows, fees and trading calendars must already be reflected in the supplied data.

[Reference cases and lesson links](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md) · [Report an issue](https://github.com/IslamBaraka90/fintech-algorithms-rs/issues)
